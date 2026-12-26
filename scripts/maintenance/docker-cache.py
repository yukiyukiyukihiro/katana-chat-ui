#!/usr/bin/env python3
"""KCUの登録済みDocker cache volumeをpreviewし、明示指定時だけ削除する。"""
from __future__ import annotations
import argparse
import json
import sys
from volume_policy import (
    CandidateRejected,
    DockerCacheError,
    DockerCli,
    PRODUCTION_POLICY,
    VolumePolicy,
    _container_references,
    _inspect_volume,
    _volume_names,
    validate_candidates,
)
from volume_inventory import _owner_evidence, _volume_record, preview_volumes


from volume_removal import remove_result_from_exit, remove_volumes


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Preview KCU's fixed Docker cache volumes; removal requires each exact name."
    )
    parser.allow_abbrev = False
    parser.add_argument(
        "--remove",
        action="append",
        choices=sorted(PRODUCTION_POLICY.allowed_names),
        metavar="EXACT_VOLUME_NAME",
        help="remove one explicitly named, allowlisted cache volume; may be repeated",
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = _parser()
    args = parser.parse_args(argv)
    docker = DockerCli()
    try:
        if args.remove:
            result = remove_volumes(args.remove, PRODUCTION_POLICY, docker)
            print(json.dumps(result, ensure_ascii=False, sort_keys=True))
            return 0 if result["success"] else 1
        result = preview_volumes(PRODUCTION_POLICY, docker)
        print(json.dumps(result, ensure_ascii=False, sort_keys=True))
        return 0
    except (CandidateRejected, DockerCacheError) as error:
        print(
            json.dumps(
                {
                    "schema_version": 1,
                    "operation": "error",
                    "error": str(error),
                },
                ensure_ascii=False,
                sort_keys=True,
            )
        )
        return 2


if __name__ == "__main__":
    sys.exit(main())

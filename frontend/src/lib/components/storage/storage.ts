import type { StorageType } from "#lib/api/types.js";

export const STORAGE_TYPE_LABEL: Record<StorageType, string> = {
	dir: "Directory",
	lvm: "LVM",
	lvmthin: "LVM-Thin",
	zfspool: "ZFS",
	nfs: "NFS",
	cephfs: "CephFS",
	rbd: "Ceph RBD",
	pbs: "Proxmox Backup",
};

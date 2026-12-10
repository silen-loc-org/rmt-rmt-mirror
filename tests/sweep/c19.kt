// Iterator and Comparable: a version number class with a compareTo, a range over versions, and a sorted set.
import java.util.TreeSet

class Version(val major: Int, val minor: Int, val patch: Int = 0) : Comparable<Version> {
    override fun compareTo(other: Version): Int {
        if (major != other.major) return major.compareTo(other.major)
        if (minor != other.minor) return minor.compareTo(other.minor)
        return patch.compareTo(other.patch)
    }

    override fun equals(other: Any?): Boolean =
        other is Version && compareTo(other) == 0

    override fun hashCode(): Int = (major * 31 + minor) * 31 + patch

    override fun toString(): String = "$major.$minor.$patch"

    companion object {
        fun parse(text: String): Version? {
            val parts = text.trim().removePrefix("v").split('.')
            if (parts.size !in 2..3) return null
            val nums = parts.map { it.toIntOrNull() ?: return null }
            return Version(nums[0], nums[1], nums.getOrElse(2) { 0 })
        }
    }
}

class VersionRange(private val from: Version, private val to: Version) : Iterable<Version> {
    override fun iterator(): Iterator<Version> = object : Iterator<Version> {
        private var cur = from

        override fun hasNext(): Boolean = cur <= to

        override fun next(): Version {
            val out = cur
            cur = if (cur.patch < 2) Version(cur.major, cur.minor, cur.patch + 1)
            else Version(cur.major, cur.minor + 1, 0)
            return out
        }
    }
}

operator fun Version.rangeTo(other: Version): VersionRange = VersionRange(this, other)

fun latestBelow(all: Collection<Version>, limit: Version): Version? =
    all.filter { it < limit }.maxOrNull()

fun main() {
    val raw = listOf("1.2", "v1.10.1", "0.9.3", "1.2.0", "x.1", "2", "1.2.5")
    val parsed = raw.map { Version.parse(it) }
    println(parsed)
    val valid = parsed.filterNotNull()
    println(valid.sorted())
    println(valid.max())
    println(valid.min())

    val set = TreeSet(valid)
    println(set.size)
    println(set.first())
    println(set.higher(Version(1, 2, 0)))
    println(set.headSet(Version(1, 2, 0)).map { it.toString() })
    println(set.contains(Version(1, 2, 0)))

    val range = Version(1, 1, 1)..Version(1, 2, 1)
    println(range.toList())
    println(range.count())
    println(Version(0, 0, 0)..Version(0, 0, 1) == Version(0, 0, 0)..Version(0, 0, 1))

    println(latestBelow(valid, Version(1, 2, 3)))
    println(latestBelow(valid, Version(0, 1, 0)))
    println(Version(3, 0) == Version(3, 0, 0))
    println(Version(3, 0).hashCode() == Version(3, 0, 0).hashCode())
    val byMinor = valid.groupBy { it.minor }.toSortedMap()
    println(byMinor.mapValues { (_, vs) -> vs.size })
    println(valid.sortedWith(compareByDescending<Version> { it.major }.thenBy { it.patch }))
    println(valid.indexOf(Version(0, 9, 3)))
    println(valid.map { it.patch }.toSet().sorted())
}

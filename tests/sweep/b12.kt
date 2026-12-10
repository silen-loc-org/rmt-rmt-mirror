// Comparable implementations: compareTo operator, sortedWith, compareValuesBy, and a version type.
class Version(val major: Int, val minor: Int, val patch: Int) : Comparable<Version> {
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
            val parts = text.split(".")
            if (parts.size != 3) return null
            val nums = parts.map { it.toIntOrNull() ?: return null }
            return Version(nums[0], nums[1], nums[2])
        }
    }
}

data class Employee(val name: String, val dept: String, val rank: Int) : Comparable<Employee> {
    override fun compareTo(other: Employee): Int =
        compareValuesBy(this, other, { it.dept }, { -it.rank }, { it.name })
}

class Interval(val lo: Double, val hi: Double) : Comparable<Interval> {
    val width: Double get() = hi - lo

    override fun compareTo(other: Interval): Int = width.compareTo(other.width)

    override fun toString(): String = "[$lo, $hi]"
}

fun newestOf(versions: List<Version>): Version? = versions.maxOrNull()

fun main() {
    val raw = listOf("1.2.3", "1.10.0", "0.9.9", "1.2.10", "bogus", "2.0.0")
    val parsed = raw.mapNotNull { Version.parse(it) }
    println(parsed)
    println(parsed.sorted())
    println(parsed.sortedDescending().first())
    println(newestOf(parsed))
    println(newestOf(emptyList()))

    val a = Version(1, 2, 3)
    val b = Version.parse("1.2.3")!!
    println(a == b)
    println(a < Version(1, 3, 0))
    println(a.compareTo(Version(1, 2, 0)))
    println(setOf(a, b).size)
    println(maxOf(a, Version(0, 9, 0)))

    val staff = listOf(
        Employee("zoe", "ops", 2),
        Employee("adam", "dev", 1),
        Employee("bea", "ops", 5),
        Employee("cal", "dev", 1)
    )
    println(staff.sorted().map { it.name })
    println(staff.sortedWith(compareBy<Employee> { it.rank }.thenBy { it.name }).map { it.name })
    println(staff.min().name)

    val intervals = listOf(Interval(0.0, 2.5), Interval(1.0, 1.5), Interval(-3.0, 0.0))
    println(intervals.sorted())
    println(intervals.max())
    println(Interval(0.0, 1.0) > Interval(0.0, 0.5))

    val ranked = staff.withIndex().sortedBy { it.value.rank }.map { "${it.index}:${it.value.name}" }
    println(ranked)
    println(Version(2, 0, 0).coerceAtMost(Version(1, 9, 9)))
    println(Version(1, 0, 0).coerceIn(Version(1, 1, 0), Version(3, 0, 0)))
}

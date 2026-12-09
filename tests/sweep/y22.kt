// Comparable: a version type with compareTo, sorting with comparators, maxOf and compareValues.
data class Version(val major: Int, val minor: Int, val tag: String? = null) : Comparable<Version> {
    override fun compareTo(other: Version): Int {
        val byMajor = major.compareTo(other.major)
        if (byMajor != 0) return byMajor
        val byMinor = minor.compareTo(other.minor)
        if (byMinor != 0) return byMinor
        return compareValues(tag, other.tag)
    }

    override fun toString(): String = "$major.$minor" + (tag?.let { "-$it" } ?: "")

    companion object {
        fun parse(s: String): Version {
            val main = s.substringBefore('-')
            val parts = main.split('.').map { it.toInt() }
            return Version(parts[0], parts[1], s.substringAfter('-', "").ifEmpty { null })
        }
    }
}

class Money(val cents: Long) : Comparable<Money> {
    override fun compareTo(other: Money): Int = cents.compareTo(other.cents)
    override fun toString(): String = "$%d.%02d".format(cents / 100, cents % 100)
}

fun main() {
    val versions = listOf("1.2", "1.10", "1.2-beta", "0.9", "2.0-rc1").map { Version.parse(it) }
    println(versions.sorted())
    println(versions.max())
    println(versions.min())
    println(versions.sortedWith(compareByDescending<Version> { it.minor }.thenBy { it.major }))
    println(Version(1, 2) < Version(1, 3))
    println(Version(1, 2, "a") > Version(1, 2))
    println(Version(3, 0) == Version(3, 0, null))
    println(maxOf(Version(1, 0), Version(0, 9)))
    val wallet = listOf(Money(1250), Money(99), Money(100_000))
    println(wallet.sorted())
    println(wallet.maxOrNull())
    println(compareValues(null, "a") < 0)
    println(compareValues("b", "a"))
    val coerced = Money(500).let { if (it < Money(300)) Money(300) else it }
    println(coerced)
    println(versions.binarySearch(Version(1, 10), compareBy { it.minor }).let { it >= -1 })
}

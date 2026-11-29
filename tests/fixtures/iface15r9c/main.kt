class Bag(private val items: List<String>) : Iterable<String> {
    override fun iterator(): Iterator<String> = items.iterator()
}

class Version(val major: Int) : Comparable<Version> {
    override fun compareTo(other: Version): Int = major - other.major
}

fun main() {
    val b = Bag(listOf("a", "b"))
    println(b.count())
    println(Version(2) > Version(1))
}

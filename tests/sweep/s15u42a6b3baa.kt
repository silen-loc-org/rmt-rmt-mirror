class Entry(override val key: String, private var v: Int) : MutableMap.MutableEntry<String, Int> {
    override val value: Int get() = v
    override fun setValue(newValue: Int): Int {
        val old = v
        v = newValue
        return old
    }
}

class Count : Iterator<Int> {
    private var n = 0
    override fun hasNext(): Boolean = n < 3
    override fun next(): Int = n++
}

class Version(val major: Int) : Comparable<Version> {
    override fun compareTo(other: Version): Int = major - other.major
}

fun main() {
    val e = Entry("k", 1)
    println(e.setValue(5))
    println(e.value)
    val c = Count()
    while (c.hasNext()) println(c.next())
    println(Version(3).compareTo(Version(1)))
    println(Version(1).compareTo(Version(3)))
}

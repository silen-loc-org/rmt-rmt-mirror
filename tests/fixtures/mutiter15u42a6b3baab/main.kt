class Cursor(private val items: List<String>) : MutableIterator<String> {
    private var index = 0

    override fun hasNext(): Boolean = index < items.size

    override fun next(): String {
        val value = items[index]
        index = index + 1
        return value
    }

    override fun remove() {
        index = index - 1
    }
}

fun main() {
    val c = Cursor(listOf("a", "b"))
    while (c.hasNext()) {
        println(c.next())
    }
}

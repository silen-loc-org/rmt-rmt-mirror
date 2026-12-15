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

fun asAny(items: ArrayList<Int>, index: Int): Any = items[index]

fun asLong(items: ArrayList<Long>, index: Int): Any = items[index]

fun plusOne(items: ArrayList<Int>, index: Int): Int = items[index] + 1

fun main() {
    val c = Cursor(listOf("a", "b"))
    while (c.hasNext()) {
        println(c.next())
    }
    val list = ArrayList<Int>()
    list.add(4)
    list.add(9)
    println(asAny(list, 1))
    println(plusOne(list, 0))
    val longs = ArrayList<Long>()
    longs.add(7L)
    println(asLong(longs, 0))
}

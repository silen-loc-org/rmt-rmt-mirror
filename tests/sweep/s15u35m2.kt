// Field descriptors in the metadata of a class (row 15u35m2): an `Array<Any?>` field and an `Array<IntArray>`
// field get their descriptor written, next to `Int`, `String` and `List` fields, which do not. A nullable `Int`
// field has its descriptor written too.
class Bag<T>(capacity: Int) {
    private val items = arrayOfNulls<Any?>(capacity)
    private var size = 0
    val label: String = "bag"
    val count: Int = 0
    val boxed: Int? = null

    fun add(x: T): Boolean {
        if (size == items.size) return false
        items[size++] = x
        return true
    }

    fun peek(): List<T> = (size - 1 downTo 0).map { items[it] as T }
}

class Grid(val cells: Array<IntArray>) {
    fun contains(v: Int): Boolean = cells.any { row -> v in row }
}

fun main() {
    val b = Bag<String>(2)
    println(b.add("a") && b.add("b") && !b.add("c"))
    println(b.peek())
    println(b.label + b.count + b.boxed)
    val g = Grid(arrayOf(intArrayOf(1, 2), intArrayOf(3)))
    println(g.contains(3))
    println(g.contains(9))
}

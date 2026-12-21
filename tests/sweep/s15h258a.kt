val DIRS: Array<Pair<Int, Int>> = arrayOf(0 to 1, 1 to 0, 0 to -1, -1 to 0)
private val rows: Array<List<String>> = arrayOf(listOf("a"), listOf("b", "c"))
var names: Array<String> = arrayOf("x")
private var boxes: Array<MutableList<Int>> = arrayOf(mutableListOf(1))
var pubRows: Array<List<String>> = arrayOf(listOf("p"))
val nullEls: Array<List<String>?> = arrayOf(null, listOf("n"))
private var hidden: Array<List<Int>> = arrayOf(listOf(7))
    get() = field
val computed: Array<Pair<Int, Int>>
    get() = arrayOf(2 to 3)
var custom: Array<List<String>> = arrayOf(listOf("c"))
    set(value) {
        field = value
    }

class Grid(val cells: Array<List<Int>>, var pairs: Array<Pair<String, Int>>) {
    private val inner: Array<Set<String>> = arrayOf(setOf("a"))
    fun first(): Int = cells[0][0] + inner.size + pairs.size
}

object Table {
    val entries: Array<Pair<Int, Int>> = arrayOf(1 to 2)
    private var marks: Array<MutableList<Int>> = arrayOf(mutableListOf(3))
    fun get(): Int = entries[0].first + marks[0][0]
}

fun main() {
    println(DIRS.size)
    println(DIRS[1].first)
    println(rows[1][0])
    println(names[0])
    boxes[0].add(2)
    println(boxes[0].size)
    pubRows = arrayOf(listOf("q"))
    println(pubRows[0][0])
    println(nullEls[1]?.get(0))
    println(hidden[0][0])
    println(computed[0].second)
    custom = arrayOf(listOf("r"))
    println(custom[0][0])
    println(Grid(arrayOf(listOf(1)), arrayOf("k" to 2)).first())
    println(Table.get())
}

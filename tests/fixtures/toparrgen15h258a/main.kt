// Top-level properties of an `Array` of generic elements: kotlinc writes a `Signature` on the field
// and on the getter, and the file facade's metadata names the field (row 15h258a).
val DIRS: Array<Pair<Int, Int>> = arrayOf(0 to 1, 1 to 0, 0 to -1, -1 to 0)
private val rows: Array<List<String>> = arrayOf(listOf("a"), listOf("b", "c"))
var names: Array<String> = arrayOf("x")
private var boxes: Array<MutableList<Int>> = arrayOf(mutableListOf(1))

fun main() {
    println(DIRS.size)
    println(DIRS[1].first)
    println(rows[1][0])
    println(names[0])
    boxes[0].add(2)
    println(boxes[0].size)
}

// Local classes that capture locals of their function (row 15u37d3): members read a parameter, a local val,
// a generic parameter and a parameter of another type; the call sites pass the locals.
fun report(items: List<String>, scale: Int): String {
    val base = 10
    class Row(val id: Int) {
        fun weight(): Int = id * scale + base
        fun names(): Int = items.size + id
        fun tag(): String = items.joinToString(",") + "#" + weight()
    }
    val rows = listOf(Row(1), Row(2), Row(3))
    return rows.map { it.weight() }.toString() + " " + Row(7).names() + " " + rows[0].tag()
}

fun main() {
    println(report(listOf("a", "b"), 4))
}

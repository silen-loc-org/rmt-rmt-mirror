// A subject-less `when` statement whose branches are `Int` increments, or a mix of increments and `Unit` calls.
fun count(text: String): Int {
    var i = 0
    var n = 0
    while (i < text.length) {
        val c = text[i]
        when {
            c.isWhitespace() -> i++
            c.isDigit() -> {
                n++
                i++
            }
            else -> i++
        }
    }
    return n
}

fun mixed(x: Int): Int {
    var k = 0
    val l = mutableListOf<Int>()
    when {
        x > 0 -> k++
        x < 0 -> { l.add(1) }
        else -> k++
    }
    return k + l.size
}

fun main() {
    println(count("a1 22 3"))
    println(mixed(1))
    println(mixed(-1))
}

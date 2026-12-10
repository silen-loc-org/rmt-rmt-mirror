// A subject-less `when` statement whose branches are increments or blocks ending with one: each branch is an `Int`
// and the `when` is typed `Int`, but its value is discarded, so kotlinc writes `iinc` in each branch and no value.
fun tokenize(src: String): Int {
    var i = 0
    var n = 0
    while (i < src.length) {
        val c = src[i]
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

fun bump(x: Int): Int {
    var k = 0
    when {
        x > 0 -> k++
        else -> k++
    }
    return k
}

// Branches of mixed types (`Int` increments and a `Unit` call): each increment's value is loaded and popped, as the
// `Unit` branch's value is; a block ending with a call is a statement.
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
    println(tokenize("a1 2"))
    println(bump(1))
    println(mixed(1))
}

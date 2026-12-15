// Statement `when`s with `Unit` branches (`else -> Unit`), next to an `if` with a `Unit` branch.
// Each branch is a `nop` or nothing, and the jumps to the end go past it.
var hits = 0
val seen = ArrayList<String>()

fun classify(o: Any?) {
    when (o) {
        is String -> {
            seen.add(o)
            hits++
        }
        is Int -> Unit
        else -> Unit
    }
}

fun bump(o: Any?) {
    when (o) {
        is String -> hits += 10
        else -> Unit
    }
}

fun main() {
    val inputs = listOf<Any?>("a", 1, 2.5, "bb", null, 3)
    for (i in inputs) {
        classify(i)
        bump(i)
    }
    println(hits)
    println(seen)
    println(seen.size)
}

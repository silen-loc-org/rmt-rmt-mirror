// A literal or a name before a lambda and a callable reference: the lambda and the reference take their
// numbers in source order, so their class names are the ones kotlinc gives (`S15u35g2bbKt$main$2`).
fun <T, R> pipeline(start: T, vararg steps: (T) -> T, finish: (T) -> R): R {
    var cur = start
    for (s in steps) cur = s(cur)
    return finish(cur)
}

fun <T> twice(start: T, step: (T) -> T, finish: (T) -> String): String = finish(step(step(start)))

fun main() {
    println(pipeline("ab", { it + it }, finish = String::length))
    val seed = "xyz"
    println(pipeline(seed, { it + "!" }, finish = String::length))
    println(pipeline(7, { it * 3 }, finish = { "v=$it" }))
    println(twice("q", { it + it }, { it.length.toString() }))
    println(twice(5, { it - 1 }, { "n$it" }))
}

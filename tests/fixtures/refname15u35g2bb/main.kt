fun <T, R> pipeline(start: T, vararg steps: (T) -> T, finish: (T) -> R): R {
    var cur = start
    for (s in steps) cur = s(cur)
    return finish(cur)
}
fun main() {
    println(pipeline("ab", { it + it }, finish = String::length))
}

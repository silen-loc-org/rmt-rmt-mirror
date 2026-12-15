fun <T> twice(start: T, step: (T) -> T, finish: (T) -> Int): Int {
    return finish(step(step(start)))
}
fun <T, R> pipeline(start: T, step: (T) -> T, finish: (T) -> R): R {
    return finish(step(start))
}
fun len(s: String): Int {
    return s.length
}
fun main() {
    println(twice("q", { it + it }, ::len))
    println(pipeline("abc", { it + it }, finish = ::len))
    println(pipeline("abc", { it.uppercase() }, finish = ::len))
}

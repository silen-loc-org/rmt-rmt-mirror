fun <T> twice(start: T, step: (T) -> T, finish: (T) -> Int): Int {
    return finish(step(step(start)))
}
fun <T, R> pipeline(start: T, step: (T) -> T, finish: (T) -> R): R {
    return finish(step(start))
}
fun main() {
    println(twice("q", { it + it }, String::length))
    println(pipeline("abc", { it + it }, finish = String::length))
    println(pipeline("abc", { it.uppercase() }, finish = String::length))
}

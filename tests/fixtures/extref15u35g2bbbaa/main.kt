fun <T> twice(start: T, step: (T) -> T, finish: (T) -> Int): Int {
    return finish(step(step(start)))
}
fun String.weight(): Int {
    return length * 3
}
fun main() {
    println(twice("q", { it + it }, String::weight))
    println(twice("abc", { it + "x" }, String::weight))
    val f: (String) -> Int = String::weight
    println(f("hello"))
}

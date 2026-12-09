fun main() {
    val numbers by lazy { (1..5).map { it * it } }
    println("before")
    println(numbers.sum())
    println(numbers.size)
}

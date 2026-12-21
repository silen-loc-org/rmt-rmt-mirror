fun takeInt(f: (Result<Int>) -> Int): Int = f(Result.success(4))

fun main() {
    println(takeInt { it.getOrDefault(0) })
}

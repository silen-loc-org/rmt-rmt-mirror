fun m4(xs: List<Result<Int>>): Int = xs.size

fun m5(): List<Result<Int>> = emptyList()

fun main() {
    println(m4(emptyList()))
    println(m5().size)
}

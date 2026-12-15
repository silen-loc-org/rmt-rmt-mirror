// `let` and `also` chains as `println` arguments, with a Long and an Int result.
fun a(): Long = 5.let { it + 1L }

fun c(): Long = 5.also { }.let { it + 2L }

fun d(): Int = 5.let { it + 1 }

fun main() {
    println(5.let { it + 1L })
    println(5.also { }.let { it + 2L })
    println(5.let { it + 1 })
    println(a())
    println(c())
    println(d())
    val q = 7.let { it * 3L }
    println(q)
}

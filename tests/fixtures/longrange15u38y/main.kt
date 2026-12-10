const val ID_MASK = (1L shl 24) - 1

fun ok(id: Int): Boolean = id.toLong() in 0..ID_MASK

fun ok2(id: Long): Boolean = id in 0..ID_MASK

fun ok3(id: Int): Boolean = id in 0..9

fun main() {
    println(ok(5))
    println(ok(-1))
    println(ok2(99L))
    println(ok3(3))
}

fun g(x: Long): Boolean = x in 1L..5
fun h(x: Long): Boolean = x in 0..7L

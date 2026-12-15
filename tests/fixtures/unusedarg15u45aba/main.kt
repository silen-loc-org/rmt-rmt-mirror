fun f(): Int = System.getenv("X")?.length ?: 3

fun main() {
    println(longArrayOf(1L, 2L).getOrElse(f()) { _ -> 5L })
    println(longArrayOf(1L, 2L).getOrElse(f() + 1) { _ -> 5L })
    println(longArrayOf(1L, 2L).getOrElse(0) { _ -> 5L })
    println(doubleArrayOf(1.0, 2.0).getOrElse(f()) { _ -> 5.0 })
}

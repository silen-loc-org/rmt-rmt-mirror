// `getOrElse` with an unused `_` lambda parameter (row 15u45aba): the argument is a temporary or a constant,
// so kotlinc emits no load, no pop and no store for it. Prints only stable values.
fun f(): Int = System.getenv("X")?.length ?: 3

fun main() {
    println(longArrayOf(1L, 2L).getOrElse(f()) { _ -> 5L })
    println(longArrayOf(1L, 2L).getOrElse(f() + 1) { _ -> 5L })
    println(longArrayOf(1L, 2L).getOrElse(0) { _ -> 5L })
    println(doubleArrayOf(1.0, 2.0).getOrElse(f()) { _ -> 5.0 })
    println(longArrayOf(1L, 2L).getOrElse(f()) { 7L })
}

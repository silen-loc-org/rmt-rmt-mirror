// `getOrElse` with an unused `_` parameter, then a later call that stores the same slot (row 15u46bc): the
// method's unused-slot removal keeps `_`'s slot. Prints only stable values.
fun f(): Int = System.getenv("X")?.length ?: 3

fun main() {
    println(longArrayOf(1L, 2L).getOrElse(f()) { _ -> 5L })
    println(longArrayOf(1L, 2L).getOrElse(f()) { 7L })
}

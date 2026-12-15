// `also` then `let` on a primitive receiver: the `also` receiver's slot is a gap below the `let` receiver (row 15u46bca).
fun main() {
    val q = 5.also { }
    println(q + 1L)
    println(5.also { }.let { it + 1L })
    val r = 7.also { }.let { it * 2 }
    println(r)
    println(3.also { }.let { it - 1 })
}

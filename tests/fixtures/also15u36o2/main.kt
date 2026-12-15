// `also` on a primitive receiver whose value is read as a primitive (row 15u36o2): a VerifyError at HEAD.
fun main() {
    val q = 5.also { }
    println(q + 1L)
    println(5.also { }.let { it + 1L })
}

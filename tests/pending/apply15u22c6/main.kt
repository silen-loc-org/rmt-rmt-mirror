// A primitive receiver of `apply` and `with` (row 15u22c6: refused).
fun main() {
    val a = 7.apply { }
    println(a)
    println(with(5) { this })
}

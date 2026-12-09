fun sq(i: Int): Int = i * i

fun main() {
    val a = Array(3, ::sq)
    println(a[2])
}

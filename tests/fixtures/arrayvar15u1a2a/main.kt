fun sq(i: Int): Int = i * i

fun main() {
    var f: (Int) -> Int = ::sq
    val a = Array(3, f)
    println(a.joinToString())
}

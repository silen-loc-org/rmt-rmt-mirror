fun sum(vararg xs: Int): Int { var t = 0; for (x in xs) t += x; return t }
fun main() {
    println(1); println(sum())
    println(2); val x = sum()
    println(x + 3); println(sum(4, 5)); println(6); println(sum())
    println(7); println(listOf<Int>())
}

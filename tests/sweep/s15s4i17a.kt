fun ai(n: Int) = Integer.valueOf(n)

fun <T> id(x: T): T = x

fun idcall(n: Int): Int = id(ai(n))

fun main() {
    println(idcall(4))
    println(idcall(-2) + 1)
}

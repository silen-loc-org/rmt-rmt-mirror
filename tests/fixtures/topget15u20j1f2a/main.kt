val arr = intArrayOf(1, 2)
val name = "n"
val num = 3
val list = listOf(1)
var count = 0

class K {
    fun g() = name
    fun h() = num
    fun l() = list.size
    fun f() = arr[0]
    fun bump() {
        count = count + 1
        count++
        count += 2
    }
    fun lam(): () -> Int = { num + count }
}

enum class E(vararg val xs: Int) { A(*arr) }

fun main() {
    val k = K()
    println(k.g())
    println(k.h())
    println(k.l())
    println(k.f())
    k.bump()
    println(count)
    println(k.lam()())
    println(E.A.xs.size)
}

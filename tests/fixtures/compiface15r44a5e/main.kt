interface I {
    companion object {
        var n = 1
        val k = "k"
        fun f() = n
        fun bump(): Int {
            n++
            n += 2
            return n + k.length
        }
    }
}

class Impl : I

fun main() {
    I.n = 4
    println(I.n)
    println(I.f())
    println(I.bump())
    I.n++
    println(I.n)
    println(I.k)
}

class Outer<U>(val u: U) {
    inner class In(var n: Int)
}

var Outer<String>.In.bumped: Int
    get() = n
    set(v) {
        n = v + 1
    }

fun main() {
    val o = Outer("a")
    val i = o.In(3)
    i.bumped = 5
    println(i.bumped)
    println(i.n)
}

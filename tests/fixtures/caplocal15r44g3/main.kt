fun f(): Int {
    var c = 1
    fun inc() { c += 2 }
    inc()
    return c
}

fun g(): Int {
    var d = 1
    fun read(): Int = d
    d = 5
    return read()
}

fun h(): String {
    var s = "a"
    fun add(x: Int): String {
        s = s + x
        return s
    }
    return add(3)
}

fun main() {
    println(f())
    println(g())
    println(h())
}

class Pq {
    var v: Int = 0
        set(value) { field = value * 2 }
    var w: Int = 1
        private set(value) { field = value + 1 }
    fun bump() { w = w + 3 }
}

var top: Int = 0
    set(value) { field = value * 3 }

fun main() {
    val p = Pq()
    p.v = 5
    p.bump()
    top = 2
    println(p.v)
    println(p.w)
    println(top)
}

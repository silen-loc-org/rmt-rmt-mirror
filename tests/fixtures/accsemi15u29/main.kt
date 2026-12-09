class Counter { var count = 0; private set; fun inc() { count++ } }

class Plain { val x: Int get() = 1 }

class Chain {
    var y = 0; get() = field; set(v) { field = v }
    var z = 0; private set(v) { field = v + 1 }
    fun bump() { z = 3 }
}

var t = 0; private set
fun bump() { t++ }

fun main() {
    val c = Counter()
    c.inc()
    c.inc()
    println(c.count)
    println(Plain().x)
    val k = Chain()
    k.y = 4
    k.bump()
    println(k.y)
    println(k.z)
    bump()
    println(t)
}

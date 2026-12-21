class Counter(var n: Int) {
    operator fun plusAssign(d: Int) {
        n += d
    }

    operator fun minusAssign(d: Int) {
        n -= d
    }

    operator fun timesAssign(d: Int) {
        n *= d
    }

    operator fun plus(d: Int): Any = "plus $d"
}

class Tally(var total: Int)

operator fun Tally.plusAssign(d: Int) {
    total += d
}

class Holder(var c: Counter)

var top = Counter(3)

fun main() {
    var c = Counter(1)
    c += 5
    c -= 2
    c *= 3
    println(c.n)
    val fixed = Counter(10)
    fixed += 1
    println(fixed.n)
    val h = Holder(Counter(4))
    h.c += 7
    println(h.c.n)
    var t = Tally(2)
    t += 3
    println(t.total)
    var list: MutableList<Int> = mutableListOf(1)
    list += 2
    println(list)
    top += 2
    println(top.n)
    var s = "a"
    s += "b"
    println(s)
}

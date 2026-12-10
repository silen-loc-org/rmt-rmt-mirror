var top = 0

class Box {
    var cur = 0

    fun next(n: Int) {
        cur = if (n < 2) n + 1
        else n + 2
    }

    fun block(n: Int) {
        cur = if (n < 2) {
            n + 1
        } else {
            n + 2
        }
    }

    fun pick(n: Int) {
        cur = when {
            n < 2 -> n + 1
            else -> n + 2
        }
    }
}

fun topNext(n: Int) {
    top = if (n < 2) n + 1
    else n + 2
}

fun local(n: Int): Int {
    var cur = 0
    cur = if (n < 2) n + 1
    else n + 2
    return cur
}

fun declared(n: Int): Int {
    val cur = if (n < 2) n + 1
    else n + 2
    return cur
}

fun main() {
    val b = Box()
    b.next(1)
    b.block(3)
    b.pick(0)
    topNext(1)
    println(b.cur)
    println(top)
    println(local(1))
    println(declared(4))
}

inline fun guarded(crossinline action: () -> Unit): Runnable = Runnable { action() }

fun counter(start: Int): Runnable {
    var acc = start
    return guarded { acc = acc * 2 + 1 }
}

fun main() {
    var hits = 0
    val r = guarded { hits++ }
    r.run()
    r.run()
    println(hits)

    var added = 0
    guarded { added += 2 }.run()
    println(added)

    var total = 1
    guarded { total = total + 1 }.run()
    println(total)

    var down = 5
    guarded { down-- }.run()
    println(down)

    var big = 10L
    guarded { big += 3L }.run()
    println(big)

    var text = "a"
    guarded { text = text + "b" }.run()
    println(text)

    var n = 1
    val read = guarded { println(n) }
    n = 5
    read.run()

    var seen = 0
    val bump = { seen++ }
    val show = guarded { println(seen) }
    bump()
    bump()
    show.run()

    val c = counter(3)
    c.run()
    c.run()
}

class Account {
    var limit: Int = 5
    var total: Long = 7L
    var name: String = "n"
}

class Holder(val acc: Account?)

fun bump(maybe: Account?) {
    maybe?.limit += 1
}

fun shrink(maybe: Account?) {
    maybe?.limit -= 2
}

fun scale(maybe: Account?) {
    maybe?.limit *= 3
}

fun grow(maybe: Account?) {
    maybe?.total += 1000L
}

fun extend(maybe: Account?) {
    maybe?.name += "x"
}

fun viaHolder(h: Holder) {
    h.acc?.limit += 10
}

fun viaLocal(a: Account?) {
    val b: Account? = a
    b?.limit += 4
}

fun show(label: String, maybe: Account?) {
    if (maybe == null) {
        println("$label null")
    } else {
        println("$label ${maybe.limit} ${maybe.total} ${maybe.name}")
    }
}

fun main() {
    val a = Account()
    bump(a)
    bump(null)
    shrink(a)
    scale(a)
    grow(a)
    extend(a)
    extend(null)
    viaHolder(Holder(a))
    viaHolder(Holder(null))
    viaLocal(a)
    viaLocal(null)
    show("a", a)
    show("none", null)
}

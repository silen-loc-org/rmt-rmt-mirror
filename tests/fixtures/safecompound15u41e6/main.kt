class Account {
    var limit: Int = 0
    var total: Long = 0L
    var name: String = ""
}

fun compound(maybe: Account?) {
    maybe?.limit += 1
}

fun minus(maybe: Account?) {
    maybe?.limit -= 2
}

fun times(maybe: Account?) {
    maybe?.limit *= 3
}

fun longs(maybe: Account?) {
    maybe?.total += 1000L
}

fun texts(maybe: Account?) {
    maybe?.name += "x"
}

fun local(a: Account?) {
    val b: Account? = a
    b?.limit += 5
}

fun main() {
    compound(Account())
    compound(null)
    minus(Account())
    times(Account())
    longs(Account())
    texts(Account())
    texts(null)
    local(Account())
    println("ok")
}

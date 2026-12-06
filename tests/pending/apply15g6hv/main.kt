package p

interface Srv {
    fun start(): Srv
}

class Impl(val n: Int) : Srv {
    override fun start(): Srv = apply { println(n) }
}

fun make(n: Int) = object : Srv {
    private val k = n + 1
    override fun start(): Srv = apply { println(k) }
}

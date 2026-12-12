interface Grantor {
    val granted: Int

    fun has(vararg ps: Int): Boolean = ps.all { it == granted }

    fun total(first: Int, vararg rest: Int): Int = first + rest.sum()

    fun abs(vararg ps: Int): Int

    fun mid(vararg xs: Int, tail: Int): Int = xs.sum() + tail
}

class User(override val granted: Int) : Grantor {
    override fun abs(vararg ps: Int): Int = ps.size + granted
}

class Quiet(override val granted: Int) : Grantor {
    override fun abs(vararg ps: Int): Int = 0
}

interface Plain {
    fun sum(vararg xs: Int): Int = xs.sum()
}

class Bare : Plain

fun main() {
    println(User(3).has(1, 2))
    println(User(3).total(1, 2, 3))
    println(User(3).abs(1))
    println(Quiet(3).has(3))
    println(Bare().sum(1, 2))
    println(User(3).mid(1, 2, tail = 4))
}

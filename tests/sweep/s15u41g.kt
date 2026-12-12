// vararg parameters of interface default methods: the DefaultImpls static, the access bridge, the
// inherited bridge of a class that does not override, and a vararg in a non-last position.
interface Grantor {
    val granted: Int

    fun has(vararg ps: Int): Boolean = ps.all { it == granted }

    fun total(first: Int, vararg rest: Int): Int = first + rest.sum()

    fun mid(vararg xs: Int, tail: Int): Int = xs.sum() + tail

    fun abs(vararg ps: Int): Int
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
    println(User(3).has(3, 3))
    println(Quiet(3).has(3))
    println(User(3).total(1, 2, 3))
    println(User(3).mid(1, 2, tail = 4))
    println(User(3).abs(1, 2))
    println(Quiet(3).abs(1))
    println(Bare().sum(1, 2, 3))
    for (cls in listOf("Grantor\$DefaultImpls", "Plain\$DefaultImpls", "Grantor", "Plain", "User", "Quiet", "Bare")) {
        val c = Class.forName(cls)
        for (m in c.declaredMethods.sortedBy { it.name + it.parameterCount }) {
            println("$cls.${m.name} varargs=${m.isVarArgs}")
        }
    }
}

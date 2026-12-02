interface D {
    val description: String
}

class S3(override val description: String) : D {
    init {
        println(description)
    }
}

open class S2(open val d: String) {
    val e = d.length
}

class S5(val d: String) {
    val e = d.length

    init {
        println(d)
    }
}

interface Named {
    fun f(): String
}

open class Spec(val location: String, val n: Int)

open class Bi(location: String, n: Int) : Spec(location, n) {
    open val multi: Named = object : Named {
        override fun f() = location + n
    }
}

fun main() {
    println(S3("a").description + S2("bc").e + S5("d").e + Bi("x", 1).multi.f())
}

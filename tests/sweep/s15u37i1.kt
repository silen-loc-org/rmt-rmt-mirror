// Reified class literals and `is`/`as` checks of a reified type argument, inlined at each call (row 15u37i1).
class Logout(val user: String)

class Outer {
    class In
}

class Box<T>(val value: T)

inline fun <reified E : Any> nameOf(): String = E::class.java.name

inline fun <reified E : Any> javaClass(): Class<E> = E::class.java

inline fun <reified E : Any> simple(): String = E::class.simpleName ?: "?"

inline fun <reified E : Any> kclass(): String = E::class.toString()

inline fun <reified E : Any> canonical(): String = E::class.java.getName()

inline fun <reified E : Any> isE(x: Any): Boolean = x is E

inline fun <reified E : Any> asE(x: Any): E = x as E

inline fun <reified E : Any> asNullable(x: Any?): E = x as E

fun useAs(x: Any): String = asE<Logout>(x).user

fun main() {
    println(nameOf<Logout>())
    println(nameOf<String>())
    println(nameOf<Int>())
    println(nameOf<Outer.In>())
    println(nameOf<Box<String>>())
    println(nameOf<IntArray>())
    println(nameOf<Array<String>>())
    println(simple<Logout>())
    println(simple<String>())
    println(javaClass<Logout>())
    println(javaClass<Int>())
    println(kclass<Logout>())
    println(canonical<Outer.In>())
    println(isE<Logout>(Logout("a")))
    println(isE<String>(Logout("a")))
    println(useAs(Logout("b")))
    val any: Any? = null
    try {
        println(asNullable<Logout>(any).user)
    } catch (e: NullPointerException) {
        println("npe")
    }
    println(asNullable<Logout>(Logout("c")).user)
}

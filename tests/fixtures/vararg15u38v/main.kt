// A `vararg` constructor parameter of a class (row 15u38v): the primary constructor's `ACC_VARARGS`,
// a member's `vararg`, a spread into the constructor call, a private constructor, a secondary one,
// a generic element and a vararg before a named parameter.
class Bag(vararg items: String) {
    private val contents: List<String> = items.toList()

    val count: Int get() = contents.size

    fun with(vararg more: String): Bag = Bag(*contents.toTypedArray(), *more)

    override fun toString(): String = contents.joinToString(",", "Bag[", "]")
}

class Nums(vararg v: Int) {
    val total: Int = v.sum()
}

class Box<T>(vararg items: T) {
    val list: List<T> = items.toList()
}

class Pri private constructor(vararg names: String) {
    val n: Int = names.size

    companion object {
        fun make(vararg s: String): Pri = Pri(*s)
    }
}

class Multi(val label: String, vararg rest: String) {
    constructor(vararg all: Int) : this("ints", *all.map { it.toString() }.toTypedArray())

    val k: Int = rest.size
}

class Mixed(vararg a: Int, b: Int) {
    val c: Int = a.size + b
}

fun main() {
    val bag = Bag("pen", "ink")
    println(bag)
    println(bag.count)
    println(bag.with("pad", "cap"))
    println(Bag().count)
    val arr = arrayOf("a", "b")
    println(Bag(*arr).count)
    println(Bag("z", *arr, "w"))
    println(Nums(1, 2, 3).total)
    println(Nums().total)
    println(Box("x", "y").list)
    println(Box<Int>().list)
    println(Pri.make("a", "b").n)
    println(Multi("L", "p").k)
    println(Multi(1, 2).k)
    println(Mixed(1, 2, b = 3).c)
}

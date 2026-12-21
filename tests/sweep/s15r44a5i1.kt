// A lateinit companion var of a class type with a user inc and dec: a statement and a value increment, a prefix
// increment inside the companion, a decrement, and reads from the outer class and from another class.
class Num(val v: Int) {
    operator fun inc(): Num = Num(v + 1)
    operator fun dec(): Num = Num(v - 1)
}

class Holder {
    companion object {
        lateinit var n: Num

        fun bump(): Num {
            n++
            return ++n
        }
    }

    fun show(): Int = n.v
}

fun main() {
    Holder.n = Num(1)
    Holder.n++
    val before = Holder.n++
    println(before.v)
    println((++Holder.n).v)
    println(Holder.bump().v)
    Holder.n--
    println(Holder.n.v)
    println(Holder().show())
}

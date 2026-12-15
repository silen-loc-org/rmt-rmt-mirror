// A callable reference to an extension on a primitive receiver (`Int::times3`) is a class, as kotlinc writes it;
// a reference to a function that returns a function type has a generic supertype with declaration-site wildcards.
fun makeAdder(k: Int): (Int) -> Int = { it + k }

fun Int.times3(): Int = this * 3

fun main() {
    val r = ::makeAdder
    println(r(2)(3))
    val ref: (Int) -> Int = Int::times3
    println(ref(7))
}

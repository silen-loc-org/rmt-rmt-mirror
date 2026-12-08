class D(val v: Int) {
    operator fun minus(o: D): D = D(v - o.v)
}

fun a(lifetime: D?, age: D): D? {
    val staleFor = lifetime?.let { age - it }
    return staleFor
}

fun b(lifetime: D?, age: D): D? {
    return lifetime?.let { age - it }
}

fun c(lifetime: D?, age: D, flag: Boolean): Int {
    val staleFor = lifetime?.let { age - it }
    return if (flag) staleFor?.v ?: 0 else 1
}

fun main() {
    println(a(D(1), D(3))?.v)
    println(b(null, D(3))?.v)
    println(c(D(1), D(3), true))
}

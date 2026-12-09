// An element store of an inline value: `Array<Char>` and `CharArray` with `uppercaseChar()`, and an `Int` sum.
fun main() {
    val cs: Array<Char> = arrayOf('a', 'b')
    cs[0] = cs[0].uppercaseChar()
    println(cs[0])
    val ds = charArrayOf('a', 'b')
    ds[1] = ds[1].uppercaseChar()
    println(ds[1])
    val ns: Array<Int> = arrayOf(1, 2)
    ns[0] = ns[0] + 1
    println(ns[0])
}

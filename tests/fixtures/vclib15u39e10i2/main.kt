// `map` over an `Array` of a value class of the module (row 15u39e10i1): the lambda reads the erased
// element, so kotlinc unboxes it with `unbox-impl` (derived from kotlinc output).
@JvmInline
value class Tag(val name: String)

fun names(tags: Array<Tag>): List<String> = tags.map { it.name }

fun main() {
    val arr = arrayOf(Tag("x"), Tag("y"))
    println(arr.map { it.name })
    println(names(arr))
}

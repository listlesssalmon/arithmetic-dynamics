# Even Reflection Construction

For even degrees we can construct polynomials with many rational preperiodic points by exploiting reflection symmetry. The idea is to make every finite fixed point rational and pick up its negative for free.

Our 15-point quartic already has this symmetry. In degree six we get a second example with 19 points, this time with six finite rational fixed points. In degree eight we get an infinite family attaining 19 points.

For some related examples see [Odd polynomials and their fibres](odd_polynomials.md). The [plain text polynomials](#plain-text-polynomials) are at the end.

## Construction

Let $d$ be even and let $A=\{a_1,\ldots,a_d\}$ be a set of nonzero rational numbers with distinct absolute values, satisfying

$$
\sum_{i=1}^d a_i^k=0
\qquad(k=1,3,5,\ldots,d-3).
$$

Define

$$
P_A(x)=\prod_{i=1}^d(x-a_i).
$$

By Newton's identities, all odd coefficients of $P_A$ vanish except possibly the linear coefficient. We can therefore write

$$
P_A(x)=Q(x^2)-Kx.
$$

The distinct absolute values ensure that $K\ne0$, since otherwise the roots of $P_A$ would occur in opposite pairs.

Now define

$$
f(x)=x+\frac{P_A(x)}K=\frac{Q(x^2)}K.
$$

Every element of $A$ is fixed, and since $f$ is even,

$$
f(-a_i)=f(a_i)=a_i.
$$

So we have $d$ finite rational fixed points, $d$ points of exact preperiod one and the fixed point at infinity. This gives at least $2d+1$ rational preperiodic points, with the maximum possible number of finite fixed points.

Any further nonzero rational preperiodic point brings its negative along too.

## Relationship with ideal PTE solutions

An ideal Prouhet–Tarry–Escott (PTE) solution of size $d$ consists of two distinct sets $A$ and $B$, each of cardinality $d$, satisfying

$$
\sum_{a\in A}a^k=\sum_{b\in B}b^k
\qquad(k=1,\ldots,d-1).
$$

In our construction we take $B=-A$. Agreement in the even powers is automatic, and we only require agreement in the odd powers through $d-3$. Thus the two sets agree in their power sums through degree $d-2$.

The usual ideal PTE identity has the two monic root polynomials differing by a constant. Here we have

$$
P_A(x)-P_{-A}(x)=-2Kx.
$$

We save one power sum equation, although requiring the two sets to be reflections of one another restricts the solutions available to us.

In degree twelve, for example, it suffices to find two disjoint sets of six positive rational numbers agreeing in their sums of first, third, fifth, seventh and ninth powers. We take one set together with the negatives of the other. Agreement in the eleventh powers is unnecessary.

## Examples

The following counts include infinity. The functional graphs have been verified using `adyn`.

| Degree | Points in $A\cup(-A)$ | Other finite points | Point at infinity | Total projective points |
|---:|---:|---:|---:|---:|
| 2 | 4 | 1 | 1 | 6 |
| 4 | 8 | 6 | 1 | 15 |
| 6 | 12 | 6 | 1 | 19 |
| 8 | 16 | 2 | 1 | 19 |
| 10 | 20 | 0 | 1 | 21 |
| 12 | 24 | 0 | 1 | 25 |
| 14 (cubic cofactor) | 22 | 0 | 1 | 23 |

### Degree 2

For the quadratic

$$
f(x)=x^2-2
$$

the fixed points are $-1$ and $2$. We also pick up $0\mapsto-2\mapsto2$, giving six points in all.

![Degree-two functional graph](../figures/reflect_d2.svg)

### Degree 4

Our existing 15-point example

$$
F(x)=\frac{x^4-26x^3-299x^2+6084x}{-1260}
$$

is already an example of this construction, although the symmetry is rather well hidden. Taking $z=2x-13$ gives

$$
\begin{aligned}
f(z)&=2F((z+13)/2)-13\\
&=z-\frac{(z+47)(z+13)(z-19)(z-41)}{10080}\\
&=\frac{-z^4+2210z^2-475969}{10080}.
\end{aligned}
$$

In these coordinates the fixed points are $-47,-13,19,41$. In addition to their negatives we get three further pairs,

$$
\pm1\mapsto-47,\qquad
\pm43\mapsto19,\qquad
\pm23\mapsto41.
$$

![Degree-four functional graph in the centred coordinates](../figures/reflect_d4.svg)

### Degree 6

The sextic in Table 4 of the [manuscript](manuscript.pdf) gets its 19 points from three completely split fibres. Each of $-37,-29,2$ is fixed and has six rational preimages. Here we get the same total with twice as many finite rational fixed points.

The sextic

$$
f(x)=\frac{x^6-875x^4+169939x^2-491625}{322560}
$$

has 19 rational preperiodic points. Its six finite fixed points are

$$
A=\{-23,-19,-1,3,15,25\}.
$$

The rather nice feature of this example becomes apparent on writing

$$
f(x)=25+\frac{(x^2-625)(x^2-81)(x^2-169)}{322560}.
$$

The fibre over 25 splits completely. In addition to the fixed points and their negatives we obtain

$$
\pm9,\ \pm13\mapsto25,\qquad \pm17\mapsto-1.
$$

![Degree-six functional graph](../figures/reflect_d6.svg)

#### An infinite family with at least 17 points

It turns out we can arrange for two of these three extra pairs to appear automatically. Take rational $p,q$ satisfying

$$
p^2+q^2=10.
$$

This is just the size-four ideal PTE problem with one side prescribed as $\{\pm1,\pm3\}$ and the other as $\{\pm p,\pm q\}$.

Put $R(x)=(x^2-p^2)(x^2-q^2)$ and $K=8(p^2q^2-9)$. Then

$$
\begin{aligned}
f(x)&=5+\frac{(x^2-25)R(x)}K\\
&=x+\frac{(x-5)(x-3)R(x+2)}K.
\end{aligned}
$$

The first expression gives $\pm p,\pm q\mapsto5$. The second gives the six fixed points

$$
5,\quad3,\quad-2\pm p,\quad-2\pm q.
$$

Counting their negatives and infinity gives at least 17 points, provided $K\ne0$ and the eight marked magnitudes are distinct and nonzero.

The circle is rationally parametrised by

$$
p=\frac{t^2-6t-1}{1+t^2},\qquad
q=\frac{3-2t-3t^2}{1+t^2}.
$$

Taking $t=2$ gives $p=-9/5$, $q=-13/5$. Scaling the coordinates by five gives the sextic above. The extra pair $\pm17$ is the part we haven't managed to arrange in general.

### Degree 8

In degree eight we can get all 19 points in an infinite family. For example, take

$$
A=\{-31,-29,-13,-11,7,21,23,33\}
$$

and

$$
f(x)=x+\frac{P_A(x)}{425779200}.
$$

Expanding gives

$$
\begin{aligned}
425779200 f(x)={}&x^8-2100x^6+1370838x^4\\
&-294145300x^2+14343490161.
\end{aligned}
$$

The additional pair is $\pm1\mapsto33$.

![Degree-eight functional graph](../figures/reflect_d8.svg)

#### An infinite family with at least 19 points

Here we can use a size-four ideal PTE solution again, this time quite differently. Choose rational $t,c,b$ satisfying

$$
b^2+2t^2=3c^2
$$

and put

$$
\begin{aligned}
A_1&=\{3t,-t,-t\pm2c\},\\
A_2&=\{2t\pm b,-2t\pm c\}.
\end{aligned}
$$

The PTE pair is $A_1$ and $-A_2$, whereas the fixed points we want are $A=A_1\cup A_2$.

To see why this works, the two PTE root polynomials have the form

$$
P_{A_1}(x)=x^4+Ux^2+Vx+W,\qquad
P_{-A_2}(x)=x^4+Ux^2+Vx+Z.
$$

In the product $P_{A_1}(x)P_{-A_2}(-x)=P_A(x)$ the only odd term is $V(Z-W)x$. This is exactly what we need for the reflection construction.

For these particular quartets, putting

$$
K=24t(t^2-c^2)^2(9t^2-c^2),\qquad
f(x)=x+\frac{P_A(x)}K
$$

also gives

$$
\begin{aligned}
K(f(x)-3t)={}&(x^2-9t^2)(x^2-b^2)\\
&\cdot\big(x^4-5(c^2+t^2)x^2+4c^4-35c^2t^2+40t^4\big).
\end{aligned}
$$

So we get $\pm b\mapsto3t$ as well. Provided $K\ne0$ and the nine marked magnitudes are distinct and nonzero, this gives at least 19 points.

One parametrisation, up to scaling, is

$$
(t,c,b)=(u^2-3v^2,\ u^2-2uv+3v^2,\ -u^2+6uv-3v^2).
$$

The example above uses $(t,c,b)=(11,9,1)$.

Both the sextic and octic families give infinitely many examples even up to rational affine conjugacy. The finitely many collisions can be discarded, and a conjugacy must preserve the centre of symmetry, so it can only be a scaling. Each fixed set allows only finitely many ways to assign the marked points and hence recover the parameters up to scaling.

### Degree 10

Taking

$$
A=\{-53,-51,-37,-19,-3,9,11,43,45,55\}
$$

and setting

$$
f(x)=x+\frac{P_A(x)}{11158821273600}
$$

gives 21 points, tying our current best. We've found plenty of examples with ten fixed points, but no infinite family of inequivalent examples attaining 21 by this method. None of the 225 examples we checked up to scaling had an additional rational preperiodic point.

![Degree-ten functional graph](../figures/reflect_d10.svg)

### Degree 12

Taking

$$
A=\{-313,-311,-247,-193,-59,-29,7,91,173,269,289,323\}
$$

and setting

$$
f(x)=x+\frac{P_A(x)}{2259220053295319482368000}
$$

gives 25 points, again tying our current best. We tried to generalise the octic family using two centred sextuples forming an ideal PTE pair. In the families we checked, imposing the additional vanishing cubic sum either gave a degenerate solution or forced reflection symmetry within each sextuple, making $K=0$.

![Degree-twelve functional graph](../figures/reflect_d12.svg)

### Degree 14 with a cubic cofactor

A completely split example would immediately give 29 points. We haven't found a suitable set of fourteen rational numbers, but we can relax the construction by allowing a cofactor $H(x)$ which need not split over the rationals. We require only that

$$
f(x)=x+\frac{P_A(x)H(x)}K
$$

be even. Each member of $A$ is still fixed and its negative maps directly to it.

For example, take

$$
\begin{aligned}
A&=\{-38,-37,-26,-19,-8,-1,3,21,24,33,36\},\\
H(x)&=x^3-12x^2-1186x+6552,\\
K&=39742007235840000.
\end{aligned}
$$

This gives

$$
\begin{aligned}
f(x)=\frac{1}{39742007235840000}\big(&x^{14}
-4921x^{12}+9321837x^{10}\\
&-8471689627x^8+3721890886798x^6\\
&-678896038007208x^4\\
&+26328150234612864x^2\\
&-65394974860959744\big).
\end{aligned}
$$

The eleven rational fixed points, their eleven negatives and infinity give exactly 23 points, tying our existing best.

![Degree-fourteen cubic cofactor construction](../figures/d14_cubiccofactor_23_001.svg)

## Plain text polynomials

These use the same coordinates as the graphs. In particular the quartic is in its centred form.

```text
Degree 2
x^2-2

Degree 4
(-x^4+2210*x^2-475969)/10080

Degree 6
(x^6-875*x^4+169939*x^2-491625)/322560

Degree 8
(x^8-2100*x^6+1370838*x^4-294145300*x^2+14343490161)/425779200

Degree 10
(x^10-7125*x^8+17044938*x^6-14990406250*x^4+3087512625861*x^2-60062233619025)/11158821273600

Degree 12
(x^12-297870*x^10+32329262967*x^8-1528324499906660*x^6+28622067890782365663*x^4-127038117845999489143470*x^2+21970866182076891982999369)/2259220053295319482368000

Degree 14
(x^14-4921*x^12+9321837*x^10-8471689627*x^8+3721890886798*x^6-678896038007208*x^4+26328150234612864*x^2-65394974860959744)/39742007235840000
```
